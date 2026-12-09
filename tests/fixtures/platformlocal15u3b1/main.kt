import java.util.stream.IntStream

fun take(s: String) = println(s)

fun main() {
    // A Java static result stored in a declared non-null local is checked under the call's text.
    val s: IntStream = IntStream.of(1)
    println(s.count())
    val t: String = java.lang.String.valueOf(1)
    println(t)
    // An inferred local of a Java static is not checked: it stays a platform type.
    val u = java.lang.String.valueOf(2)
    println(u)
    val al = ArrayList<String>()
    al.add("a")
    al.add("b")
    // `ArrayList` members with a generic result: checked when stored, or passed to a non-null parameter.
    val x = al.get(0)
    take(al.get(1))
    val it2 = al.iterator()
    println(it2.hasNext())
    val q = al.removeAt(0)
    println(q)
    // A member result used as a dispatch receiver or passed to `Any?` is not checked.
    println(al.get(0))
    println(al.iterator().hasNext())
    val n = ArrayList<Int>()
    n.add(7)
    // A primitive local of a generic member result is unboxed after its check.
    val g = n.get(0)
    println(g + 1)
    val h: Int = n.get(0)
    println(h)
    val m: String? = al.get(0)
    println(m)
    println(x.length)
}
