// A destructuring declaration of an element of a generic list: the erased `List.get` result is cast
// to its class before `component1()` is called.
fun <A, B> pairs(a: List<A>, b: List<B>): List<Pair<A, B>> = a.zip(b)

fun triples(): List<Triple<String, Int, String>> = listOf(Triple("a", 1, "x"), Triple("b", 2, "y"))

fun main() {
    val xs = triples()
    val (p, q, r) = xs[1]
    println("$p $q $r")
    val (n1, a1) = pairs(listOf("n"), listOf(3))[0]
    println("$n1 $a1")
    val (s, t) = listOf(Pair("k", 2.5)).first()
    println("$s $t")
}
