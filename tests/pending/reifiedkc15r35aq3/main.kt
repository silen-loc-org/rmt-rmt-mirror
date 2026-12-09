inline fun <reified R : Any> kc() = R::class

fun main() {
    println(kc<String>())
    println(kc<Int>())
}
