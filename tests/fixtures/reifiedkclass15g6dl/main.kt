package p

import kotlin.reflect.KClass

class EnumParam<T : Enum<T>>(val clz: KClass<T>)
class Spec(val name: String, val n: Int)

inline fun <reified T : Enum<T>> param() = EnumParam(T::class)
inline fun <reified T> spec() = Spec(T::class.java.name, 1)
