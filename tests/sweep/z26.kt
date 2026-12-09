// run, also, takeIf, takeUnless, with, let on primitive receivers, mixing Int and Long results.
data class Pt(val x: Int, val y: Long)

fun main() {
    val p = Pt(3, 4L).also { println("made ${it.x}") }
    println(p.run { x * y + 1 })
    println(p.takeIf { it.x > 2 }?.y)
    println(p.takeUnless { it.x > 2 }?.y)
    val n: Int = 9.takeIf { it % 2 == 1 } ?: 0
    println(n)
    println(8.takeUnless { it % 2 == 0 } ?: -8)
    val s = "  padded  ".trim().takeIf { it.isNotEmpty() }?.uppercase()
    println(s)
    val count = listOf(1, 2, 3).also { println("size ${it.size}") }.count { it > 1 }
    println(count)
    val ch = 'k'.takeIf { it.isLetter() }?.let { it.code + 1 }
    println(ch)
    val r = with(p) { x + y.toInt() }
    println(r)
    val chain = 5.let { it * 2 }.also { println("chain $it") }.run { this + 1L }
    println(chain)
    val d = 2.5.takeUnless { it < 0 }?.times(4) ?: 0.0
    println(d)
    println(p.copy(y = p.y * 2).run { "$x:$y" })
}
