import java.util.concurrent.ConcurrentHashMap
import java.util.function.Predicate

class Key(val name: String)

fun cmap(): Int {
    val m = ConcurrentHashMap<String, Int>()
    return m.computeIfAbsent("k") { k -> k.length }
}

fun predicate(): Boolean {
    val p = Predicate<Key> { it.name == "x" }
    return p.test(Key("x"))
}

fun inherited(): Boolean {
    val s = HashSet<String>()
    s.add("a")
    return s.removeIf { it.isEmpty() }
}

fun runner(): Runnable = Runnable { }

fun comparing(): Comparator<String> = Comparator<String> { a, b -> a.length - b.length }

fun main() {
    println(cmap())
    println(predicate())
    println(inherited())
    runner().run()
    println(comparing().compare("ab", "c"))
}
