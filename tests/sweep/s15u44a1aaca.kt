data class Click(val x: Int, val y: Int)

fun main() {
    val clicks = mutableListOf<Click>()
    clicks += Click(1, 2)
    clicks += Click(5, 0)
    println(clicks.maxByOrNull { it.x }?.let { "max x at ${it.x}" })
    println(clicks.minByOrNull { it.y }?.let { "min y at ${it.y}" })
    val same = Click(1, 2) == Click(1, 2)
    println(same)
    val code = 'a'.code
    println(code)
    println(clicks.maxByOrNull { it.y }?.let { it.x + it.y })
}
