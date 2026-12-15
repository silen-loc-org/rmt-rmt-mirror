data class Click(val x: Int, val y: Int)
fun main() {
    val clicks = mutableListOf<Click>()
    clicks.add(Click(1, 2))
    val s = clicks.maxByOrNull { it.x }?.let { "max x at ${it.x}" }
    println(s)
    println(clicks.maxByOrNull { it.x }?.let { "max x at ${it.x}" })
}
