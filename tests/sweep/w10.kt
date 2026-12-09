data class V(val x: Int, val y: Int) { operator fun plus(o: V) = V(x + o.x, y + o.y); operator fun times(k: Int) = V(x * k, y * k) }
fun main() { val v = V(1, 2) + V(3, 4) * 2; println(v); println(v.copy(y = 0)); println(v == V(7, 10)); println(v.hashCode() == V(7, 10).hashCode()) }
