// A value class that implements `Comparable<Self>`: the boxed class implements the interface, its `compareTo` is an
// instance method that calls the static `compareTo-<hash>` over the underlying value, and a `compareTo(Object)`
// bridge unboxes the argument (derived from kotlinc 2.4.21 output).
@JvmInline
value class Version(val raw: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int = raw.compareTo(other.raw)
}

@JvmInline
value class Label(val text: String) : Comparable<Label> {
    override fun compareTo(other: Label): Int = text.length - other.text.length
}

fun pick(a: Comparable<Version>, b: Version): Int = a.compareTo(b)

fun main() {
    val a = Version(3)
    val b = Version(5)
    println(a < b)
    println(a.compareTo(b))
    println(pick(a, b))
    println(listOf(b, a).sorted())
    println(listOf(Label("ccc"), Label("a")).sorted())
}
