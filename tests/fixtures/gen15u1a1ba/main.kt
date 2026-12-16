inline fun <T> gi(i: T): T = i

fun main() {
    val a = Array<Int>(3, ::gi)
    println(a.joinToString())
}
