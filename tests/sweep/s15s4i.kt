import java.util.ArrayList
import java.util.Optional

fun String.ext() { println(this) }

fun listRemove(): Boolean {
    val l = ArrayList<String>()
    l.add("a")
    l.add("")
    return l.removeIf { it.isEmpty() }
}

fun optString() {
    val o = Optional.of("abc")
    o.ifPresent { s -> println(s.length) }
}

fun optInt() {
    val p: Optional<Int> = Optional.of(3)
    p.ifPresent { n -> println(n) }
}

fun main() {
    "abc".ext()
    println(listRemove())
    optString()
    optInt()
    val s: (String, Any?) -> String = { a, b -> a + b }
    println(s("a", 1))
    println(s("b", true))
}
