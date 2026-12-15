data class Click(val x: Int, val y: Int)

fun main() {
    val clicks = mutableListOf<Click>()
    clicks += Click(1, 2)
    println(clicks.maxByOrNull { it.x }?.let { "max x at ${it.x}" })
    val same = Click(1, 2) == Click(1, 2)
    println(same)
    val code = 'a'.code
    println(code)
}
