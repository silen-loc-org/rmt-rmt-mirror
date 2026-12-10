// Chat room: a sealed message type, a mutable room with listeners held in a LinkedHashSet, and string templates over generic fields.
sealed class Msg(val author: String) {
    class Text(author: String, val body: String) : Msg(author)
    class Join(author: String) : Msg(author)
    class Leave(author: String, val reason: String?) : Msg(author)
}

class Room(val name: String, capacity: Int) {
    private val capacity = capacity
    private val members = LinkedHashSet<String>()
    private val history = mutableListOf<Msg>()

    fun post(msg: Msg): Boolean {
        when (msg) {
            is Msg.Join -> {
                if (members.size >= capacity) return false
                members.add(msg.author)
            }
            is Msg.Leave -> members.remove(msg.author)
            is Msg.Text -> if (msg.author !in members) return false
        }
        history.add(msg)
        return true
    }

    fun members(): Set<String> = members

    fun transcript(): List<String> = history.map { m ->
        when (m) {
            is Msg.Text -> "${m.author}: ${m.body}"
            is Msg.Join -> "+${m.author}"
            is Msg.Leave -> "-${m.author}" + (m.reason?.let { " ($it)" } ?: "")
        }
    }
}

class Pair2<A, B>(val first: A, val second: B) {
    override fun toString(): String = "<$first|$second>"
}

fun main() {
    val room = Room("lobby", capacity = 2)
    val script = listOf(
        Msg.Join("ana"),
        Msg.Join("ben"),
        Msg.Join("cy"),
        Msg.Text("ana", "hi all"),
        Msg.Text("cy", "can I join?"),
        Msg.Leave("ben", "tired"),
        Msg.Join("cy"),
        Msg.Text("ben", "still here?"),
        Msg.Leave("ana", null),
        Msg.Text("cy", "bye"),
    )
    val accepted = script.map { room.post(it) }
    println(accepted)
    println(room.members())
    room.transcript().forEach(::println)

    val counts = script.groupingBy { it::class.simpleName }.eachCount()
    println(counts)
    println(script.filterIsInstance<Msg.Text>().sumOf { it.body.length })
    val rejected = script.zip(accepted).filter { !it.second }.map { it.first.author }
    println("rejected by ${rejected.joinToString()}")

    val p = Pair2(room.name, room.members().size)
    println(p)
    println(Pair2(Msg.Join("x").author, null))
    println(listOf(Pair2(1, 'a'), Pair2(2, 'b')).map { it.second })
    println(room.members().first() + "/" + room.members().last())
    println(script.lastOrNull { it is Msg.Leave }?.author)
    println((script[2] as Msg.Join).author.uppercase())
    println(script.indexOfFirst { it is Msg.Text && it.body.endsWith("?") })
    println(script.distinctBy { it.author }.size)
}
