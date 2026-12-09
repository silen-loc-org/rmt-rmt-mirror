enum class Color(val rgb: Int) { RED(0xFF0000), GREEN(0x00FF00), BLUE(0x0000FF) }
fun listColors() { for (c in Color.values()) println("${c.name} ${c.ordinal} ${c.rgb}"); println(Color.valueOf("GREEN").rgb) }
fun total(xs: IntArray): Int { var s = 0; for (x in xs) s += x; return s }
fun main() { listColors(); val a = intArrayOf(4, 5); println(total(a)); println(total(a) + 1) }
