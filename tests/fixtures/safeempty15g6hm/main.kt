class C {
    fun h(s: String): Boolean? = s.isEmpty()
    fun i(s: String?): Boolean? = s?.isEmpty()
    fun j(s: String?): Any? = s?.isEmpty()
    fun k(s: String?): Boolean? {
        return s?.isEmpty()
    }
}
