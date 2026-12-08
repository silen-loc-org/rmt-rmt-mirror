class Box<T>(val c: Class<*>)

object M {
    inline fun <reified T : Any> make() = Box<T>(T::class.java)
    inline fun plain() = Box<String>(String::class.java)
    fun <T> notInline() = Box<T>(String::class.java)
}

fun <T> take(b: Box<T>) = b

inline fun <reified T : Any> one(flag: Boolean) = take(if (flag) M.make<T>() else M.make<T>())

inline fun <reified T : Any> two(flag: Boolean) = take(if (flag) M.plain() else M.plain())

inline fun <reified T : Any> three(flag: Boolean) = take(if (flag) M.notInline<T>() else M.notInline<T>())

fun four(flag: Boolean) = take(if (flag) M.make<String>() else M.make<String>())

inline fun <T : Any> six(flag: Boolean) = take(if (flag) M.plain() else M.plain())

fun main() {
    println(one<String>(true).c)
    println(two<String>(true).c)
    println(three<String>(true).c)
    println(four(true).c)
    println(six<String>(true).c)
}
