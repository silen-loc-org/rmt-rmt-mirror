import kotlin.properties.Delegates

class Account(val id: String, opening: Long) {
    var limit: Long by Delegates.vetoable(500L) { _, old, new ->
        println("limit $old -> $new?")
        new >= 0
    }

    fun show(): String = "$id $limit"

    fun raise(v: Long) {
        limit = v
    }

    companion object {
        const val MIN_OPEN = 10L
        var created = 0

        fun open(id: String, opening: Long): Account {
            created++
            return Account(id, opening)
        }
    }
}

fun main() {
    val acc = Account.open("ACC-1", 100)
    acc.raise(20)
    println(acc.show())
}
