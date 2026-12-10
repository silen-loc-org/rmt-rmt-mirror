// Enum with properties and a when over it, a per-enum map of counters, and enum ordering helpers.
enum class Priority(val weight: Int, val code: Char) {
    LOW(1, 'l'),
    NORMAL(5, 'n'),
    HIGH(10, 'h'),
    CRITICAL(50, 'c');

    fun escalate(): Priority = when (this) {
        LOW -> NORMAL
        NORMAL -> HIGH
        HIGH, CRITICAL -> CRITICAL
    }

    fun isUrgent(): Boolean = weight >= HIGH.weight
}

enum class Status { OPEN, WORKING, DONE, DROPPED }

data class Ticket(val id: Int, val priority: Priority, val status: Status, val title: String)

fun summarize(tickets: List<Ticket>): Map<Priority, Int> {
    val counts = java.util.EnumMap<Priority, Int>(Priority::class.java)
    for (t in tickets) counts[t.priority] = (counts[t.priority] ?: 0) + 1
    return counts
}

fun parsePriority(code: Char): Priority? = Priority.entries.firstOrNull { it.code == code }

fun statusLabel(s: Status): String = when (s) {
    Status.OPEN -> "open"
    Status.WORKING -> "in progress"
    Status.DONE -> "done"
    Status.DROPPED -> "dropped"
}

fun main() {
    val tickets = listOf(
        Ticket(1, Priority.LOW, Status.OPEN, "typo"),
        Ticket(2, Priority.CRITICAL, Status.WORKING, "outage"),
        Ticket(3, Priority.NORMAL, Status.DONE, "refactor"),
        Ticket(4, Priority.HIGH, Status.OPEN, "login bug"),
        Ticket(5, Priority.LOW, Status.DROPPED, "old idea"),
        Ticket(6, Priority.HIGH, Status.WORKING, "slow query")
    )

    println(summarize(tickets))
    println(tickets.filter { it.priority.isUrgent() }.map { it.id })
    println(Priority.LOW.escalate().escalate().escalate().escalate())
    println(Priority.entries.map { it.code }.joinToString(""))
    println(parsePriority('h'))
    println(parsePriority('z'))

    val open = tickets.filter { it.status == Status.OPEN || it.status == Status.WORKING }
    println(open.sortedByDescending { it.priority.weight }.map { "${it.id}:${statusLabel(it.status)}" })
    println(Status.entries.associateWith { s -> tickets.count { it.status == s } })

    println(Priority.valueOf("NORMAL").ordinal)
    println(Priority.HIGH.compareTo(Priority.LOW))
    println(Priority.entries.maxByOrNull { it.weight }?.name)
    println(Priority.CRITICAL.name.lowercase().replaceFirstChar { it.uppercaseChar() })

    val byStatus = tickets.groupBy { it.status }.mapValues { (_, v) -> v.map { it.title } }
    println(byStatus[Status.OPEN])
    println(byStatus.keys.sortedBy { it.ordinal })
    val totalWeight = tickets.sumOf { it.priority.weight }
    println("weight=$totalWeight")
    println(Ticket(9, Priority.LOW, Status.DONE, "x").copy(priority = Priority.HIGH).priority.code)
    println(Status.valueOf("DONE") == Status.DONE)
    println(runCatching { Status.valueOf("LATER") }.isFailure)
}
