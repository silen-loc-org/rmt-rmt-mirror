// Value class over Int in sorting, extremes and grouping, with generic comparators and maxByOrNull.
@JvmInline
value class Rating(val stars: Int) {
    fun isTop(): Boolean = stars >= 5
}

data class Review(val author: String, val rating: Rating, val words: Int)

fun <T> topBy(xs: List<T>, score: (T) -> Int): T? = xs.maxByOrNull(score)

fun <T, K : Comparable<K>> bucketize(xs: List<T>, key: (T) -> K): Map<K, List<T>> =
    xs.groupBy(key).toSortedMap()

fun average(rs: List<Rating>): Double = if (rs.isEmpty()) 0.0 else rs.sumOf { it.stars }.toDouble() / rs.size

fun <T> ranked(xs: List<T>, by: Comparator<T>): List<Pair<Int, T>> =
    xs.sortedWith(by).mapIndexed { i, x -> (i + 1) to x }

fun main() {
    val reviews = listOf(
        Review("ana", Rating(4), 120),
        Review("ben", Rating(5), 45),
        Review("cy", Rating(2), 300),
        Review("dee", Rating(5), 80),
        Review("eli", Rating(3), 15),
    )
    println(reviews.first().rating)
    println(reviews.map { it.rating })
    println(topBy(reviews) { it.rating.stars })
    println(topBy(reviews) { it.words })
    println(topBy(emptyList<Review>()) { it.words })
    println(average(reviews.map { it.rating }))
    println(average(emptyList()))
    println(reviews.filter { it.rating.isTop() }.map { it.author })

    val byRating = bucketize(reviews) { it.rating.stars }
    println(byRating.keys)
    println(byRating.mapValues { it.value.map { r -> r.author } })
    val tops = bucketize(reviews) { it.rating.isTop() }
    println(tops.mapValues { it.value.size })

    val sorted = reviews.sortedWith(compareByDescending<Review> { it.rating.stars }.thenBy { it.words })
    println(sorted.map { it.author })
    println(ranked(reviews, compareBy<Review> { it.rating.stars }.thenByDescending { it.author }))
    println(ranked(listOf(Rating(1), Rating(3)), compareBy<Rating> { it.stars }))
    println(reviews.minByOrNull { it.rating.stars }?.author)
    println(reviews.maxOf { it.rating.stars })
    println(reviews.sumOf { it.words })
    println(reviews.map { it.rating.stars }.maxOrNull())
    println(reviews.map { it.rating }.sortedBy { it.stars }.first())

    val ratings = listOf(Rating(2), Rating(2), Rating(5))
    println(ratings.distinct())
    println(ratings.groupingBy { it }.eachCount())
    println(ratings.toSet().size)
    println(ratings.indexOf(Rating(5)))
    println(ratings.count { it == Rating(2) })
    println(ratings.zip(reviews) { r, rv -> "${rv.author}:${r.stars}" })
    val nullable: List<Rating?> = listOf(null, Rating(4), null)
    println(nullable.maxByOrNull { it?.stars ?: 0 })
    println(nullable.filterNotNull().sumOf { it.stars })
    println(Review("zed", Rating(1), 0))
    println(Review("zed", Rating(1), 0) == Review("zed", Rating(1), 0))
    println(bucketize(listOf("bb", "a", "cc")) { it.length })
}
