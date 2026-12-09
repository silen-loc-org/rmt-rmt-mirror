// A `run` on a primitive that is the result of an inline call (row 15u36o3: refused).
fun main() {
    val chain = 5.let { it * 2 }.also { println("chain $it") }.run { this + 1L }
    println(chain)
}
