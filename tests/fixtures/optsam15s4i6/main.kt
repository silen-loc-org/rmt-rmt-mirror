import java.util.Optional
import java.util.concurrent.Executors
import java.util.function.Predicate

fun optMap(): Int {
    val o = Optional.of("abc")
    return o.map { s -> s.length }.orElse(0)
}

fun optFilter(): Boolean {
    val o = Optional.of("abc")
    return o.filter { s -> s.length > 1 }.isPresent
}

fun streamMap(): Long {
    val s = java.util.Arrays.stream(arrayOf("a", "bb"))
    return s.map { x -> x.length }.count()
}

fun predCtor(): Boolean {
    val p = Predicate<String> { it.isEmpty() }
    return p.test("a")
}

fun runnable() {
    val r = Runnable { println("r") }
    r.run()
}

fun thread() {
    val t = Thread { println("t") }
    t.run()
}

fun submit() {
    val ex = Executors.newSingleThreadExecutor()
    ex.submit { println("s") }
    ex.shutdown()
}

fun comparing(): Comparator<String> = Comparator<String> { a, b -> a.length - b.length }

fun main() {
    println(optMap())
    println(optFilter())
    println(streamMap())
    println(predCtor())
    runnable()
    thread()
    submit()
    println(comparing().compare("ab", "c"))
}
