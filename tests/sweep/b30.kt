// Grouping and partitioning: groupBy, partition, zipWithNext, and pairs in a set, over a small event log.
data class Event(val user: String, val action: String, val at: Int)

fun sessions(events: List<Event>): List<Pair<Int, Int>> =
    events.map { it.at }.sorted().zipWithNext { a, b -> a to b }.filter { (a, b) -> b - a <= 3 }

fun transitions(events: List<Event>): Set<Pair<String, String>> {
    val out = HashSet<Pair<String, String>>()
    for ((_, evs) in events.groupBy { it.user }) {
        val sorted = evs.sortedBy { it.at }
        sorted.zipWithNext().forEach { (a, b) -> out.add(a.action to b.action) }
    }
    return out
}

fun splitByThreshold(xs: List<Int>, t: Int): Pair<List<Int>, List<Int>> = xs.partition { it >= t }

fun main() {
    val events = listOf(
        Event("ann", "login", 1),
        Event("ben", "login", 2),
        Event("ann", "view", 3),
        Event("ann", "buy", 9),
        Event("ben", "view", 4),
        Event("cy", "login", 12),
        Event("ben", "logout", 5),
        Event("cy", "view", 13)
    )

    val byUser = events.groupBy { it.user }
    for ((user, list) in byUser.toSortedMap()) {
        println("$user: ${list.map { it.action }}")
    }

    val byAction = events.groupingBy { it.action }.eachCount()
    println(byAction.toSortedMap())

    println(sessions(events))
    println(transitions(events).sortedBy { it.first + it.second })

    val (fast, slow) = events.partition { it.at < 5 }
    println("fast=${fast.size} slow=${slow.size}")
    val (logins, others) = events.partition { it.action == "login" }
    println(logins.map { it.user } to others.size)

    val (small, large) = splitByThreshold(listOf(3, 15, 7, 22, 1), 10)
    println(small)
    println(large)

    val gaps = events.map { it.at }.zipWithNext { a, b -> b - a }
    println(gaps)
    println(gaps.maxOrNull())

    val pairsSeen = mutableSetOf<Pair<String, String>>()
    for (e in events) pairsSeen += e.user to e.action
    println(pairsSeen.size)
    println(pairsSeen.count { it.second == "view" })

    val firstByUser = events.groupBy { it.user }.mapValues { (_, v) -> v.minBy { it.at }.action }
    println(firstByUser.toSortedMap())
    val lastAt = events.groupBy({ it.action }, { it.at }).mapValues { it.value.max() }
    println(lastAt.toSortedMap())
    println(events.zipWithNext().count { (a, b) -> a.user == b.user })
}
