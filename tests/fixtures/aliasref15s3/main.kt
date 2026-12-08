typealias P = Pair<String, String?>

fun a(xs: List<P>): Map<String, List<String?>> = xs.groupBy(P::first, P::second)

fun b(xs: List<P>): Map<String, List<P>> = xs.groupBy(P::first)

fun c(xs: List<P>): Map<String, P> = xs.associateBy(P::first)

fun main() {
    val xs = listOf("a" to "b", "a" to null)
    println(a(xs))
    println(b(xs))
    println(c(xs))
}
