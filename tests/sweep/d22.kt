// equals, hashCode and toString of data classes with generic and value-class fields.
@JvmInline
value class Email(val address: String)

@JvmInline
value class Age(val years: Int)

data class Envelope<T>(val to: Email, val payload: T, val priority: Int = 0)

data class Wrapper<A, B>(val left: A, val right: B?)

data class Matrix(val rows: List<IntArray>) {
    override fun equals(other: Any?): Boolean = other is Matrix && rows.size == other.rows.size &&
        rows.indices.all { rows[it].contentEquals(other.rows[it]) }

    override fun hashCode(): Int = rows.sumOf { it.contentHashCode() }
}

data class Labeled<T : Comparable<T>>(val label: String, val value: T)

fun <T> dedupe(xs: List<T>): List<T> = xs.distinct()

fun main() {
    val a = Envelope(Email("a@x"), 1)
    val b = Envelope(Email("a@x"), 1)
    val c = Envelope(Email("b@x"), 1)
    println(a)
    println(a == b)
    println(a == c)
    println(a.hashCode() == b.hashCode())
    println(setOf(a, b, c).size)
    println(dedupe(listOf(a, b, c)).map { it.to.address })

    val nested = Envelope(Email("n@x"), Envelope(Email("m@x"), listOf(Age(3))))
    println(nested)
    println(nested.copy(priority = 5))
    println(nested.payload.payload.single().years)
    println(nested == nested.copy())

    val w1 = Wrapper("k", 2L)
    val w2 = Wrapper("k", 2L)
    println(w1 == w2)
    println(w1)
    println(Wrapper<String, Int?>("none", null))
    println(Wrapper(Age(9), 'q'))
    println(Wrapper(listOf(1), listOf(Age(2))).equals(Wrapper(listOf(1), listOf(Age(2)))))
    println(Wrapper(Email("e"), null).hashCode() == Wrapper(Email("e"), null).hashCode())

    val m1 = Matrix(listOf(intArrayOf(1, 2), intArrayOf(3)))
    val m2 = Matrix(listOf(intArrayOf(1, 2), intArrayOf(3)))
    println(m1 == m2)
    println(m1.hashCode() == m2.hashCode())
    println(m1.equals(Matrix(listOf(intArrayOf(1)))))

    val l1 = Labeled("speed", 3.5)
    val l2 = Labeled("speed", 3.5)
    println(l1 == l2)
    println(l1)
    println(Labeled("name", "zed").copy(label = "other"))
    println(listOf(Labeled("n", 'c'), Labeled("n", 'c')).distinct().size)
    println(Labeled("v", Age(4).years))
    println(Labeled("cmp", Email("x").address).value.length)

    val byKey = mutableMapOf(Wrapper("a", 1) to "first")
    byKey[Wrapper("a", 1)] = "second"
    println(byKey)
    println(byKey.size)
    val envs = listOf(Envelope(Email("z@x"), Age(5)), Envelope(Email("y@x"), Age(6), 2))
    println(envs)
    println(envs.sortedBy { it.to.address }.map { it.payload })
    println(envs.groupBy { it.priority })
    println(Envelope(Email("q"), null as String?))
    println(Envelope(Email("q"), 1.0).payload + 0.5)
}
