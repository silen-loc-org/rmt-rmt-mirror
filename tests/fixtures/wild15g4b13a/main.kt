class Final
open class Open

fun a1(x: List<String>): Int = 1
fun a2(x: List<Any>): Int = 1
fun a3(x: List<Final>): Int = 1
fun a4(x: List<Open>): Int = 1
fun a5(x: List<Int>): Int = 1
fun <T> a6(x: List<T>): Int = 1
fun <T> a7(x: Comparable<T>): Int = 1
fun a8(x: Comparable<String>): Int = 1
fun a9(x: Comparable<Final>): Int = 1
fun a10(x: Comparable<Any>): Int = 1
fun <T> a11(x: MutableList<T>): Int = 1
fun a12(x: Map<String, Open>): Int = 1
fun a13(x: Array<out Open>): Int = 1
fun a14(x: List<out Final>): Int = 1
fun a15(x: Array<out Open>): Int = 1
fun a16(x: Array<in Open>): Int = 1
fun a17(x: Array<String>): Int = 1
fun a18(x: Array<out String>): Int = 1
fun a19(x: Array<String>): Array<String> = x

fun main() {
    println(a1(listOf("a")))
    println(a6(listOf(1)))
}
