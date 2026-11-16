class C<T>(val v: T) {
    fun a(): T = v
    fun b(x: T): Int = 1
    fun c(x: Int): T = v
    fun e(x: Int): Int = x
}

fun <T> top(x: T): T = x

fun main() {
    val c = C("s")
    println(c.a())
    println(c.b("q"))
    println(c.c(2))
    println(top(3))
}
