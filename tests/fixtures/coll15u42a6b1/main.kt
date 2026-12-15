// Element `remove` on a Java collection of boxed `Int`: `remove(element)` (`Object`), not Java's
// `remove(int)` (row 15u42a6b1).
class L : ArrayList<Int>()

fun main() {
    val al = ArrayList<Int>()
    al.add(3)
    al.add(4)
    println(al.remove(3))
    println(al)
    val ml = mutableListOf(1, 2, 3)
    println(ml.remove(3))
    println(ml)
    val hs = HashSet<Int>()
    hs.add(3)
    println(hs.remove(3))
    val sa = ArrayList<String>()
    sa.add("a")
    println(sa.remove("a"))
    sa.add("b")
    println(sa.removeAt(0))
    val l = L()
    l.add(3)
    l.add(4)
    println(l.remove(3))
    println(l.size)
}
