fun a(x: Int): Int = maxOf(x, 0)
fun b(x: Int): Int = minOf(x, 1)
fun c(x: Int): Int = maxOf(0, x)
fun d(x: Int): Int {
    return maxOf(x, 0)
}
fun e(a: Int, b: Int): Int = maxOf(a, b)
fun main() { println(a(1)); println(b(2)); println(c(3)); println(d(4)); println(e(5, 6)) }
