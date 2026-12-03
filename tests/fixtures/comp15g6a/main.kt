class Status(val code: Int) {
    val successful by lazy { SUCCESSFUL.contains(code) }

    fun inRange(): Boolean = SUCCESSFUL.contains(code)

    companion object {
        val SUCCESSFUL = 200..299

        fun make(code: Int): Status = Status(code)
    }
}

fun main() {
    println(Status(200).successful)
    println(Status(200).inRange())
    println(Status.SUCCESSFUL.first)
}
