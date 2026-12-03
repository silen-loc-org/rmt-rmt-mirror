class Status(val code: Int, val clientGenerated: Boolean) {
    companion object {
        @JvmField val CONTINUE = Status(100, false)

        val withConstructors by lazy {
            listOf(Status(1, false), Status(2, true)).filterNot { it.clientGenerated }
        }

        val withFields by lazy {
            listOf(CONTINUE, CONTINUE).filterNot { it.clientGenerated }
        }
    }
}

class Holder {
    val fields by lazy {
        listOf(Status.CONTINUE, Status.CONTINUE).filterNot { it.clientGenerated }
    }
}

fun main() {
    println(Status.withConstructors.size)
    println(Status.withFields.size)
    println(Holder().fields.size)
}
