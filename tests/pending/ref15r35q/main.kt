interface Filter

fun interface Provider<T> : () -> T? {
    override fun invoke(): T?
}

object Custom {
    operator fun invoke(header: String, provider: () -> String?): Filter = object : Filter {}

    operator fun invoke(header: String, provider: Provider<String>) = Custom(header, provider::invoke)
}

object Basic {
    operator fun invoke(provider: () -> String?): Filter = Custom("Authorization", provider)

    operator fun invoke(provider: Provider<String>) = Custom("Authorization", provider::invoke)
}

fun main() {
    println(Basic(Provider { "x" }) != null)
}
