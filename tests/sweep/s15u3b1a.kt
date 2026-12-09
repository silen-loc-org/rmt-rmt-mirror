// Platform values of generic Java members stored in locals, and `==` on a generic `Int!` result.
import java.util.stream.IntStream

fun take(s: String) = println("take $s")

fun main() {
    val s: IntStream = IntStream.of(1, 2)
    println(s.count())
    val t: String = java.lang.String.valueOf(7)
    println(t)
    val al = ArrayList<String>()
    al.add("a")
    al.add("b")
    val x = al.get(0)
    take(al.get(1))
    val it2 = al.iterator()
    println(it2.hasNext())
    val q = al.removeAt(0)
    println(q + x)
    val n = ArrayList<Int>()
    n.add(4)
    n.add(2)
    val g = n.get(0)
    println(g + 1)
    val li = n.listIterator()
    while (li.hasNext()) {
        if (li.next() == 2) println("two")
    }
    println(n)
}
