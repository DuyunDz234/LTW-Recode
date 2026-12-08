/**
 * Created by: artDev
 * Copyright (c) 2025 artDev, SerpentSpirale, CADIndie.
 * For use under LGPL-3.0
 */

#ifndef POJAVLAUNCHER_MAIN_H
#define POJAVLAUNCHER_MAIN_H

#include <GLES3/gl3.h>
#include "libraryinternal.h"

int get_buffer_index(GLenum buffer);
int get_base_buffer_index(GLenum buffer);
GLenum get_base_buffer_enum(int buffer_index);

INTERNAL void ltw_note_element_buffer(GLuint name);
INTERNAL GLuint ltw_tracked_element_buffer(void);

#endif //POJAVLAUNCHER_MAIN_H
