package p

import kotlin.reflect.KClass

inline fun <reified T : Any> kc(): KClass<T> = T::class
