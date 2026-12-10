// A lambda whose parameter is `Nothing` is a class of its own, as kotlinc makes it: its `invoke` takes
// `java.lang.Void` and its class has a `Signature` (row 15u39j2). The lambdas are created and never called.
fun <T> pick(c: Boolean, f: (T) -> Int): Int = if (c) 7 else 8

fun main() {
    val g: (Nothing) -> Int = { 4 }
    println(pick(true, g))
    println(pick<Nothing>(false) { 3 })
    println(pick<Nothing>(true) { 5 })
}
