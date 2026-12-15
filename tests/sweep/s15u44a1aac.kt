data class Click(val x: Int, val y: Int)

fun main() {
    val clicks = mutableListOf<Click>()
    clicks.add(Click(1, 2))
    clicks.add(Click(5, 6))
    val s = clicks.maxByOrNull { it.x }?.let { "max x at ${it.x}" }
    println(s)
    println(clicks.maxByOrNull { it.x }?.let { "max x at ${it.x}" })
    println(clicks.maxByOrNull { it.y }?.let { it.x + it.y })
}
