import java.util.UUID

interface Named {
    fun name(): String
}

class Spec(val a: (String) -> UUID, val b: (UUID) -> String) {
    fun required(name: String, description: String? = null): String = name + description
}

@Deprecated("old")
class Holder(val id: Int = 1) {
    private val objects = mutableMapOf<String, Any>()

    companion object {
        fun make(suffix: String?) = object : Named {
            private val full = Spec(UUID::fromString, UUID::toString)
                .required("name" + (suffix?.let { "-$it" } ?: ""))

            override fun name(): String = full
        }
    }

    operator fun set(key: String, value: Any?) {
        value?.let { objects[key] = value } ?: objects.remove(key)
    }
}

@Suppress("DEPRECATION")
fun main() {
    println(Holder.make("a").name())
    println(Holder.make(null).name())
}
