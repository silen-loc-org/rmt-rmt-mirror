class Status(val code: Int) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (javaClass != other?.javaClass) return false

        other as Status

        return code == other.code
    }

    override fun hashCode(): Int = code
}

fun main() {
    println(Status(1) == Status(1))
}
