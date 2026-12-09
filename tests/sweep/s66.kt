class V(val x: Int, val y: Int) { operator fun plus(o: V) = V(x + o.x, y + o.y); override fun toString() = "($x,$y)" }
fun main() { println(V(1, 2) + V(3, 4)) }
