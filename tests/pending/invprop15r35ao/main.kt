import java.util.UUID

class Req(val tag: String)

class Lens<IN, OUT>(val name: String, val get: (IN) -> OUT) {
    operator fun <R : IN> invoke(value: OUT, target: R): R = target
    operator fun invoke(target: IN): OUT = get(target)
}

class Spec<OUT>(val parse: (String) -> OUT, val show: (OUT) -> String) {
    fun required(name: String): Lens<Req, OUT> = Lens(name) { r -> parse(r.tag) }
}

object Header {
    fun <OUT> map(parse: (String) -> OUT, show: (OUT) -> String) = Spec(parse, show)
}

interface Store {
    operator fun <R : Req> invoke(value: UUID, target: R): R
    operator fun invoke(target: Req): UUID
}

class Holder {
    companion object {
        fun lensForStore(storeId: String?): Store = object : Store {
            private val X_HTTP4K_CONTEXT = Header.map(UUID::fromString, UUID::toString)
                .required("x-http4k-context" + (storeId?.let { "-$it" } ?: ""))

            override fun <R : Req> invoke(value: UUID, target: R): R = X_HTTP4K_CONTEXT(value, target)

            override fun invoke(target: Req): UUID = X_HTTP4K_CONTEXT(target)
        }
    }
}

fun main() {
    val o = Holder.lensForStore("s")
    println(o(Req("8c4b2b68-7b1e-4f25-9b1e-000000000001")))
}
