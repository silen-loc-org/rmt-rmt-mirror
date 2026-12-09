inline fun <reified R : Any> kc() = R::class
inline fun f() = String::class

fun main() {
    println(kc<String>())
    println(kc<Int>())
    val x = f()
    println(x)
}
