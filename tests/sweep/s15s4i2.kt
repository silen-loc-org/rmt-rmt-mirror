import java.util.ArrayList
import java.util.HashSet
import java.util.Vector

// Row 15s4i7: receivers that check (ArrayList) and that do not (Vector, HashSet) a lambda's input.
fun listRemove(): Boolean {
    val l = ArrayList<String>()
    l.add("a")
    return l.removeIf { it.isEmpty() }
}

fun vectorRemove(): Boolean {
    val v = Vector<String>()
    v.add("a")
    return v.removeIf { it.isEmpty() }
}

fun setRemove(): Boolean {
    val s = HashSet<String>()
    s.add("a")
    return s.removeIf { it.isEmpty() }
}

// Row 15s4i18: a nullable Int local read with `!!`.
fun bangLocal() {
    val n: Int = 3
    val x: Int? = n
    println(x!!)
}

fun main() {
    println(listRemove())
    println(vectorRemove())
    println(setRemove())
    bangLocal()
}
