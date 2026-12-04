package p

class Direct : (String) -> Int {
    override fun invoke(s: String): Int = s.length
}

class NotOverride : (Any) -> Int {
    override fun invoke(a: Any): Int = 0
    fun invoke(s: String): Int = s.length
}
