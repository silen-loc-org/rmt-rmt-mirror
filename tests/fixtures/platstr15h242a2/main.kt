import java.util.*

fun lists() {
    val ll = LinkedList<Int>(); ll.add(3)
    println("a ${ll.get(0)} b")
    println("a ${ll[0]} b")
    val v = Vector<Int>(); v.add(4)
    println("a ${v[0]} b")
    println("a ${v.get(0)} b")
    val al = ArrayList<Int>(); al.add(5)
    println("a ${al[0]} b")
    val s = Stack<Int>(); s.push(6)
    println("a ${s.peek()} b")
    println("a ${s[0]} b")
}

fun others() {
    println("g ${Integer.getInteger("nope.prop")} h")
    val m = HashMap<String, Long>(); m["k"] = 5L
    println("m ${m.get("k")} ${m.get("z")}")
    val tm = TreeMap<Int, Int>(); tm[1] = 2
    println("t ${tm.firstKey()} ${tm.ceilingKey(5)}")
}

fun main() {
    lists()
    others()
}
