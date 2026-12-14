// A lambda over a value class of the module, given to `sortedWith` (a SAM-converted Comparator): its parameters
// are typed as the underlying `Long`, not as `Cents`, so the body reads the wrong type (VerifyError). Row 15u39e12a.
@JvmInline
value class Cents(val raw: Long)

operator fun Cents.compareTo(o: Cents): Int = raw.compareTo(o.raw)

fun main() {
    val sorted = listOf(Cents(40), Cents(-3), Cents(12)).sortedWith { a, b -> a.compareTo(b) }
    println(sorted.map { it.raw })
}
