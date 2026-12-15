// Collection subclasses: `size` (`getSize`), `contains`, `indexOf`, `remove(element)` with an
// `instanceof` check for a non-`Any?` element, and `removeAt` (the bridge of `remove(int)`)
// (row 15u42a6b).
class L<T> : ArrayList<T>()

class S : ArrayList<String>()

class I : ArrayList<Int>()

class H<T> : HashSet<T>()

fun main() {
    val l = L<String>()
    l.add("a")
    l.add("b")
    println(l.size)
    println(l.removeAt(0))
    println(l.size)
    val s = S()
    s.add("x")
    s.add("y")
    println(s.size)
    println(s.contains("x"))
    println(s.indexOf("y"))
    println(s.lastIndexOf("z"))
    println(s.remove("x"))
    println(s.removeAt(0))
    println(s.size)
    val i = I()
    i.add(3)
    i.add(4)
    println(i.contains(3))
    println(i.indexOf(4))
    println(i.removeAt(0))
    println(i.size)
    val h = H<Int>()
    h.add(5)
    println(h.contains(5))
    println(h.size)
}
