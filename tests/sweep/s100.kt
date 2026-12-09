fun main() { val l = arrayListOf(1, 2, 3); val it = l.listIterator(); while (it.hasNext()) { if (it.next() == 2) it.remove() }; println(l) }
