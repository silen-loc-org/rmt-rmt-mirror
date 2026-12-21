class W<T>(val v: T)
fun f(w: W<Int?>): Int = w.v ?: 0
fun main() {
    val a: W<Int?> = W(5)
    println(f(a))
    val b: W<Int?> = W(null)
    println(f(b))
}
