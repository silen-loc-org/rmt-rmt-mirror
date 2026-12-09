import java.util.function.Predicate
import java.util.function.Function

class Key(val name: String)

fun pred(): Boolean {
    val p = Predicate<Key> { it.name == "x" }
    return p.test(Key("x"))
}

fun predString(): Boolean {
    val p = Predicate<String> { it.isEmpty() }
    return p.test("a")
}

fun func(): Int {
    val f = Function<String, Int> { it.length }
    return f.apply("abc")
}

fun comparing(): Comparator<String> = Comparator<String> { a, b -> a.length - b.length }

fun runner(): Runnable = Runnable { }

fun interface KStr {
    fun call(s: String): Int
}

fun kfi(): Int {
    val k = KStr { it.length }
    return k.call("xy")
}

fun main() {
    println(pred())
    println(predString())
    println(func())
    println(comparing().compare("ab", "c"))
    runner().run()
    println(kfi())
}
