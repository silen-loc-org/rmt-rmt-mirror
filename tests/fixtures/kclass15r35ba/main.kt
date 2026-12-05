import kotlin.reflect.KClass

class Param(val type: KClass<*>)

inline fun <reified T : Any> param(): Param = Param(T::class)

fun main() {
    println(param<String>().type.java.name)
    println(Param(Int::class).type.java.name)
}
