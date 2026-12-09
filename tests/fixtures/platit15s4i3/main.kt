import java.util.function.Predicate

fun removing(): Boolean {
    val s = HashSet<String>()
    s.add("a")
    return s.removeIf { it.isEmpty() }
}

fun predString(): Boolean {
    val p = Predicate<String> { it.isEmpty() }
    return p.test("x")
}

fun predLength(): Boolean {
    val p = Predicate<String> { it.length > 2 }
    return p.test("xyz")
}

fun comparing(): Comparator<String> = Comparator<String> { a, b -> a.compareTo(b) }

fun runner(): Runnable = Runnable { }

fun main() {
    println(removing())
    println(predString())
    println(predLength())
    println(comparing().compare("a", "b"))
    runner().run()
}
