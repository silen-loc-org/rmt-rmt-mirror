// A local function that calls another local function, both taking the member's `this` (row 15u37e).
class Box(private val k: Int) {
    fun twice(x: Int): Int {
        fun a(y: Int): Int = y + k
        fun b(y: Int): Int = a(y) + a(y)
        return b(x)
    }
}

fun main() {
    println(Box(4).twice(5))
}
