@JvmInline
value class W(val x: Int = 5)

fun main() {
    val w = W()
    val v = W(7)
    println(w.x + v.x)
}
