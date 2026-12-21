import java.awt.GridBagConstraints
import java.awt.Insets
import java.awt.Point
class Q : Point(3, 4) {
    fun set(v: Int) { y = v }
    fun bump() { this.y += 2 }
}
fun make(): Point = Point(1, 1)
fun safeCopy(p: Point?, v: Int) { p?.y = v }
fun grid(g: GridBagConstraints) { g.gridx++; g.weightx += 0.25; g.insets = Insets(1, 2, 3, 4) }
fun main() {
    val p = Point(1, 2)
    p.y = 5
    p.x += 3
    p.y += 0
    make().y = 3
    safeCopy(null, 1)
    safeCopy(p, 9)
    val q = Q()
    q.set(7)
    q.bump()
    val g = GridBagConstraints()
    grid(g)
    println(p.x); println(p.y); println(q.x); println(q.y)
    println(g.gridx); println(g.weightx); println(g.insets)
}
