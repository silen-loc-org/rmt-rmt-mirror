import java.awt.GridBagConstraints
import java.awt.Insets
import java.awt.Point
fun make(): Point = Point(1, 1)
fun d(g: GridBagConstraints) { g.weightx = 1.5 }
fun e(g: GridBagConstraints) { g.weightx += 0.5 }
fun ins(g: GridBagConstraints) { g.insets = Insets(1, 2, 3, 4) }
fun insNull(g: GridBagConstraints) { g.insets = null }
fun fill(g: GridBagConstraints, v: Int) { g.fill = v }
fun grid(g: GridBagConstraints) { g.gridx++ }
fun call() { make().y = 3 }
fun safe(p: Point?) { p?.y = 1 }
fun safeCopy(p: Point?, v: Int) { p?.y = v }
fun readOther(p: Point, q: Point) { p.y = q.x }
fun main() {
    val g = GridBagConstraints()
    d(g); e(g); ins(g); insNull(g); fill(g, 2); grid(g); call()
    safe(null); safe(Point(0, 0)); safeCopy(Point(1, 1), 4)
    readOther(Point(5, 6), Point(7, 8))
    println(g.weightx); println(g.fill); println(g.gridx); println(g.insets)
}
