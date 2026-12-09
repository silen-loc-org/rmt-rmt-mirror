// Comparable<T> implementations: a class with compareTo, a data class over Long, generic largest.
class Version(val major: Int, val minor: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int {
        if (major != other.major) return major.compareTo(other.major)
        return minor - other.minor
    }
    override fun toString(): String = "v$major.$minor"
}

data class Score(val points: Long) : Comparable<Score> {
    override fun compareTo(other: Score): Int = points.compareTo(other.points)
}

fun <T : Comparable<T>> largest(xs: List<T>): T {
    var best = xs[0]
    for (x in xs) if (x > best) best = x
    return best
}

fun main() {
    val vs = listOf(Version(1, 4), Version(2, 0), Version(1, 10))
    println(vs.sorted())
    println(largest(vs))
    println(vs[0] < vs[1])
    println(vs.maxOrNull())
    val scores = listOf(Score(5L), Score(-2L), Score(9_000_000_000L))
    println(largest(scores))
    println(scores.min())
    println(Score(3L) == Score(3L))
    println(Score(3L).compareTo(Score(4L)))
    val names = listOf("pear", "apple", "fig")
    println(largest(names))
    println(names.sortedBy { it.length })
    println(largest(listOf(2.5, -1.0)))
    println(Version(3, 1) >= Version(3, 1))
    println(largest(listOf('x', 'b')))
}
