# Builds the ltwperf kernels. Preferred implementation is the Rust crate in
# rust/ltwperf; when cargo (or the required Rust target) is unavailable the C
# fallback in tinywrapper/ltwperf_fallback.c is compiled instead.

set(LTW_RUST_DIR "${CMAKE_SOURCE_DIR}/../rust")
set(LTW_RUST_CRATE "${LTW_RUST_DIR}/ltwperf")
set(LTW_FORCE_C_FALLBACK OFF CACHE BOOL "Skip the Rust kernels and use the C fallback")

set(LTW_RUST_LIB "")
if(NOT LTW_FORCE_C_FALLBACK)
    find_program(LTW_CARGO_EXE cargo)
    if(LTW_CARGO_EXE)
        if(ANDROID)
            if(ANDROID_ABI STREQUAL "arm64-v8a")
                set(LTW_RUST_TRIPLE "aarch64-linux-android")
            elseif(ANDROID_ABI STREQUAL "armeabi-v7a")
                set(LTW_RUST_TRIPLE "armv7-linux-androideabi")
            elseif(ANDROID_ABI STREQUAL "x86")
                set(LTW_RUST_TRIPLE "i686-linux-android")
            elseif(ANDROID_ABI STREQUAL "x86_64")
                set(LTW_RUST_TRIPLE "x86_64-linux-android")
            endif()
        else()
            execute_process(
                COMMAND rustc -vV
                OUTPUT_VARIABLE LTW_RUSTC_VERSION
                OUTPUT_STRIP_TRAILING_WHITESPACE
                ERROR_QUIET
            )
            string(REGEX MATCH "host: ([^\n]+)" LTW_RUST_HOST_MATCH "${LTW_RUSTC_VERSION}")
            if(CMAKE_MATCH_1)
                set(LTW_RUST_TRIPLE "${CMAKE_MATCH_1}")
            endif()
        endif()
    endif()

    if(LTW_RUST_TRIPLE)
        message(STATUS "LTW: building ltwperf Rust kernels for ${LTW_RUST_TRIPLE}")
        set(LTW_CARGO_ENV "")
        if(CMAKE_C_COMPILER)
            string(TOUPPER "${LTW_RUST_TRIPLE}" LTW_RUST_TRIPLE_UPPER)
            string(REPLACE "-" "_" LTW_RUST_TRIPLE_ENV "${LTW_RUST_TRIPLE_UPPER}")
            list(APPEND LTW_CARGO_ENV "CC_${LTW_RUST_TRIPLE_ENV}=${CMAKE_C_COMPILER}")
            if(CMAKE_AR)
                list(APPEND LTW_CARGO_ENV "AR_${LTW_RUST_TRIPLE_ENV}=${CMAKE_AR}")
            endif()
        endif()
        execute_process(
            COMMAND ${CMAKE_COMMAND} -E env ${LTW_CARGO_ENV}
                    ${LTW_CARGO_EXE} build --release --target ${LTW_RUST_TRIPLE}
            WORKING_DIRECTORY "${LTW_RUST_CRATE}"
            RESULT_VARIABLE LTW_CARGO_RESULT
            OUTPUT_QUIET
            ERROR_QUIET
        )
        if(LTW_CARGO_RESULT EQUAL 0)
            set(LTW_RUST_LIB "${LTW_RUST_CRATE}/target/${LTW_RUST_TRIPLE}/release/libltwperf.a")
        else()
            message(WARNING "LTW: cargo build failed for ${LTW_RUST_TRIPLE}, using C fallback kernels")
        endif()
        set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
            "${LTW_RUST_CRATE}/Cargo.toml"
            "${LTW_RUST_CRATE}/src/lib.rs")
    elseif(NOT ANDROID)
        # No cargo or unknown host triple; nothing to do, fallback below.
    else()
        message(WARNING "LTW: no Rust target for ANDROID_ABI ${ANDROID_ABI}, using C fallback kernels")
    endif()
endif()

if(LTW_RUST_LIB)
    add_library(ltwperf STATIC IMPORTED GLOBAL)
    set_target_properties(ltwperf PROPERTIES IMPORTED_LOCATION "${LTW_RUST_LIB}")
    set(LTWPERF_LINK ltwperf)
else()
    add_library(ltwperf_fallback STATIC "${CMAKE_SOURCE_DIR}/ltwperf_fallback.c")
    target_include_directories(ltwperf_fallback PUBLIC "${CMAKE_SOURCE_DIR}")
    set(LTWPERF_LINK ltwperf_fallback)
endif()
