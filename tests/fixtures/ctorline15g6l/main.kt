data class D(
    val a: Int,
    val b: String,
    val c: Long
)
class E(
    val x: Int,
    private val y: Int
) {
    fun s() = x + y
}
fun main() {
    println(D(1, "b", 3L))
    println(E(1, 2).s())
}
